# SC Rich Presence

*[English version](README.md)*

Une application gratuite et open source (MIT) qui affiche ta session Star Citizen dans ton statut Discord : où tu es, ce que tu pilotes et ce que tu fais, mis à jour pendant que tu joues. Elle est faite par un joueur, pour les joueurs, et elle est encore jeune : bugs et idées sont les bienvenus dans les [issues](https://github.com/raidoudou/star-citizen-rpc/issues).

<p align="center">
  <img src="docs/presence.gif" alt="Une carte de profil Discord dont le statut Star Citizen change : menu principal, à pied à Levski, aux commandes d'un Corsair en saut quantique avec compte à rebours, atterrissage sur Nyx I en mode VTOL, minage à Aberdeen, puis mort par manque d'oxygène" width="640">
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

## Ce que voient tes amis

Depuis Star Citizen 5.0, le jeu partage beaucoup d'informations sur ta session par sa télémétrie locale, et l'application en utilise presque tout.

D'abord, où tu es : le système, la planète ou la lune, la ville ou la station, avec une photo du lieu quand il y en a une. Dans l'espace, où le jeu ne nomme pas de lieu, la petite image affiche le logo de la juridiction où tu te trouves (People's Alliance, UEE, Hurston, Crusader, ArcCorp ou microTech), et la marque du vaisseau en zone non gouvernée.

Ensuite, ce que tu fais :

- à pied, en EVA, en vol, posé, au volant d'un véhicule, ou debout dans ton vaisseau ;
- ton vaisseau, avec sa photo, et ton poste à bord : pilote, copilote, artilleur, tourelle ou équipage ;
- le saut quantique, avec la destination, la longueur du saut et un compte à rebours jusqu'à l'arrivée ;
- l'atterrissage, avec le mode VTOL et ton altitude pendant la descente ;
- le travail de ton vaisseau : minage, récupération, scan ou ravitaillement ;
- « En combat » quand ton vaisseau est touché ou verrouillé par un missile (sortir les armes ne suffit pas) ;
- à terre ou mort, depuis quand, et la cause quand le jeu la donne, comme le manque d'oxygène ;
- ton contrat suivi avec ses objectifs et son échéance, ton CrimeStat, et la prison ;
- le menu principal avec le canal et la version du jeu (`LIVE 5.0`, `PTU 5.0`), ainsi qu'Arena Commander et Star Marine.

Si tu le veux, la carte peut aussi afficher tes kills et tes morts de la session (`K3/D1`) et ton solde d'aUEC. Survole les images sur Discord pour en voir plus : le chemin complet du lieu et, pour ton vaisseau, son mode, sa vitesse, son carburant, sa coque et ses boucliers.

Deux boutons s'affichent sous la carte, dans cet ordre : ton profil RSI, si tu l'actives, qui porte ton solde d'aUEC quand il tient dedans ; la page de ton organisation, ou celle de l'application si tu n'en as pas mis ; et « Join the 'Verse! », vers l'inscription au jeu, s'il reste une place. Avec ton profil RSI et sans organisation, les deux derniers alternent toutes les 30 secondes.

« Join the 'Verse! » mène au lien officiel, sans parrainage. Dans les réglages, tu peux y mettre ton propre code de parrainage, choisir celui du créateur de l'application pour le soutenir (il reçoit alors des récompenses de RSI), ou masquer le bouton.

Sans télémétrie (désactivée, ou un build plus ancien du jeu), l'application se rabat sur `Game.log`. Tu gardes le système et la zone, la région du serveur, le menu principal et les modes de jeu, à terre ou mort, ton contrat, la prison, ton pseudo, et tes kills et tes morts.

L'onglet **Présence** montre un aperçu de la carte en direct. La fenêtre prend la couleur du profil choisi : bleu pour Public, noir pour Discret, orange pour Complet, blanc pour Personnalisé. Un thème sombre garde ces couleurs en plus foncé ; il suit celui du système, ou se choisit dans **Réglages**.

Trois profils règlent tout d'un clic : **Public** (le réglage de départ), **Discret**, contre le stream sniping, qui n'affiche ni vaisseau, ni lieu, ni destination, ni serveur, ni pseudo, et **Complet**, qui affiche tout sauf ton solde d'aUEC. Avec **Personnalisé**, chaque information a son propre interrupteur, et tes choix sont gardés quand tu changes de profil.

Un clic sur l'image du vaisseau ou du lieu ouvre sa page sur le [Star Citizen Wiki](https://starcitizen.tools).

L'onglet **Session** garde le bilan de ta dernière session : véhicules pilotés, lieux visités, sauts, kills et morts. Il reste sur ton ordinateur.

<p align="center">
  <img src="docs/screenshot-app.fr.png" alt="L'onglet Présence de l'application : l'image du vaisseau, l'aperçu Discord, le choix du profil et ce qu'il montre ou masque" width="380">
  <img src="docs/screenshot-session.fr.png" alt="L'onglet Session en thème sombre : durée de la session, sauts quantiques, kills et morts, véhicules pilotés et lieux visités" width="380">
</p>

## Installation

1. Télécharge le dernier installeur Windows (`.exe`) sur la page [Releases](https://github.com/raidoudou/star-citizen-rpc/releases/latest).
2. Windows SmartScreen peut afficher « Windows a protégé votre ordinateur », car l'installeur n'est pas encore signé avec un certificat payant. Clique sur **Informations complémentaires**, puis **Exécuter quand même**.
3. Lance l'application. Elle tourne dans la zone de notification, et l'application Discord pour ordinateur doit être ouverte.

L'application cherche les mises à jour au démarrage, puis toutes les 6 heures. Par défaut, elle te demande avant d'en installer une. Dans **Réglages**, section **Mises à jour**, tu peux choisir de les installer quand le jeu est fermé ou tout de suite, et vérifier à tout moment. L'installation redémarre l'application en quelques secondes.

Pour qu'elle démarre avec Windows, coche **Lancer au démarrage de Windows** dans **Réglages**.

## Activer la télémétrie

L'application fonctionne avec `Game.log` seul, mais l'essentiel de ce qui précède vient de la télémétrie : ça vaut bien deux minutes.

Au premier lancement, une courte introduction t'aide à choisir un profil et les boutons sous ta carte, à préparer le jeu, et te demande si l'application peut envoyer cette télémétrie à Discord. Tu peux la revoir depuis les **Réglages**. Tant que tu n'as pas accepté, elle ne lit pas la télémétrie et utilise seulement `Game.log`. Tu peux changer ta réponse à tout moment dans l'onglet **Télémétrie**.

Ouvre ensuite l'onglet **Télémétrie** et clique sur **Activer**. L'application ajoute quatre clés à `user.cfg` : `grpc.client.server.enabled`, `grpc.client.server.address` (`127.0.0.1:50051`, donc seule ta machine peut s'y connecter), `grpc.client.server.port` et `server.game.telemetry.enabled`. Chaque version du jeu ignore les clés qu'elle ne connaît pas. Relance ensuite le jeu. L'application lit le port réel dans `Game.log`.

Dans les options du jeu, active aussi **Game Telemetry** (section FOIP, tout en bas). Le jeu crée alors une passphrase et la garde dans ton profil (`user\client\0\Profiles\default\attributes.xml`). L'application la lit à chaque connexion : tu n'as rien à copier, et une passphrase régénérée est prise en compte toute seule. Laisse **Game Telemetry Actions** désactivé et **Local Services Access** sur **Local Only** : l'application ne fait que lire, et ne déclenche jamais d'action en jeu.

**Désactiver** retire ces lignes ou remet leurs valeurs d'origine. Tes autres modifications de `user.cfg` restent intactes.

> [!NOTE]
> Si un build du jeu ne démarre aucun serveur de télémétrie, l'onglet **Diagnostic** affiche « Télémétrie indisponible dans ce build du jeu ». L'application utilise alors `Game.log` et repasse d'elle-même sur la télémétrie dès que le jeu la propose.

## Pourquoi la carte peut avoir quelques secondes de retard

Discord accepte 5 mises à jour toutes les 20 secondes, et chacune l'oblige à recharger les images de la carte. Trop d'envois d'affilée, et il affiche un « ? » à leur place pendant un moment. L'application envoie donc au plus une mise à jour toutes les 4 secondes, toujours avec l'état le plus récent. Quand seul un nombre change (altitude, solde, kills), elle attend 15 secondes, et une minute entière quand seule une infobulle change. Le Discord de tes amis peut ajouter quelques secondes par-dessus.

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
- Le solde d'aUEC n'apparaît que si tu l'actives dans le profil Personnalisé. Garde en tête que ton profil Discord est public.
- L'application ne communique qu'avec le client Discord local et avec GitHub, pour ses mises à jour et ses données (règles du log, vaisseaux, liste d'images). Discord charge les images de la carte depuis ce dépôt, via le CDN jsDelivr.

## Linux

Windows est la plateforme principale ; Linux est pris en charge au mieux (AppImage et `.deb`). Indique le dossier du jeu dans les réglages : l'application lit alors le log et la télémétrie, et essaie le socket Discord standard. Elle ne détecte pas Wine, Proton ni Lutris, et Discord en Flatpak peut ne pas fonctionner.

## Contribuer

Voir [CONTRIBUTING.md](CONTRIBUTING.md) (en anglais) pour corriger une règle du log, ajouter un vaisseau ou lancer les tests. Un vaisseau absent de la carte, ou une photo que tu préfères, c'est une bonne première contribution.

## Licence

Le code et les fichiers propres au projet sont sous licence [MIT](LICENSE).

La licence ne couvre pas le contenu Star Citizen : les images de [`assets/game/`](assets/game/README.md) (vaisseaux, lieux, planètes, logos de constructeurs et de juridictions, logo Star Citizen et une capture en jeu) et les logos de `assets/fankit/` appartiennent à Cloud Imperium Rights LLC et Cloud Imperium Rights Ltd. ou à leurs propriétaires respectifs, et sont utilisés dans le cadre du Fankit Agreement. Les images issues du [Star Citizen Wiki](https://starcitizen.tools) sont aussi sous [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), tout comme leurs versions adaptées ici ; chacune est créditée dans [assets/game/CREDITS.md](assets/game/CREDITS.md). Les noms de Star Citizen, des vaisseaux et le reste du contenu du jeu leur appartiennent aussi.

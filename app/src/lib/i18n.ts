export type Lang = "fr" | "en";
export type Dict = Record<string, string>;

export const FR: Dict = {
  "app.title": "SC Rich Presence",
  "app.paused": "Présence en pause",
  "app.unofficial":
    "Application communautaire, non affiliée à Cloud Imperium Games (CIG) ni à Roberts Space Industries.",

  "update.available": "Mise à jour disponible :",
  "update.install": "Installer",
  "update.later": "Plus tard",
  "update.installing": "Installation…",
  "tab.settings": "Réglages",
  "tab.diagnostic": "Diagnostic",
  "tab.telemetry": "Télémétrie",

  "settings.show": "Afficher dans la présence",
  "settings.show_activity": "Activité",
  "settings.show_ship": "Vaisseau",
  "settings.show_role": "Rôle à bord",
  "settings.show_system": "Système",
  "settings.show_zone": "Zone",
  "settings.show_quantum": "Saut quantique",
  "settings.show_session_time": "Durée de session",
  "settings.show_region": "Région serveur",
  "settings.show_handle": "Pseudo RSI",
  "settings.show_profile_button": "Bouton Profil RSI",
  "settings.show_uec": "Solde aUEC",
  "settings.show_uec_note": "visible publiquement sur ton profil Discord",
  "settings.org_url": "Lien de l'organisation",
  "settings.org_url_hint": "URL https:// affichée en bouton (optionnel)",
  "settings.language": "Langue",
  "settings.autostart": "Lancer au démarrage de Windows",
  "settings.save_failed": "Impossible d'enregistrer les réglages.",
  "settings.autostart_failed": "Impossible de modifier le lancement au démarrage.",

  "preview.title": "Aperçu Discord",
  "preview.playing": "Joue à",
  "preview.game_name": "Star Citizen",
  "preview.idle": "Aucune présence publiée pour le moment (jeu fermé ou en pause).",
  "preview.remaining": "restant",
  "preview.elapsed": "écoulé",
  "preview.demo": "Mode démo : état d'exemple, rien n'est envoyé à Discord.",

  "diag.game": "Jeu",
  "diag.game_none": "Jeu non détecté",
  "diag.game_unknown": "détecté (dossier inconnu)",
  "diag.log": "Journal (Game.log)",
  "diag.telemetry": "Télémétrie",
  "diag.discord": "Discord",
  "diag.discord_ok": "Connecté",
  "diag.discord_off": "Non connecté",
  "diag.data": "Version des données",
  "diag.state_ok": "OK",
  "diag.state_waiting": "En attente",
  "diag.state_off": "Inactif",

  "log.missing": "Game.log introuvable : lance le jeu ou choisis son dossier.",
  "log.waiting_game": "En attente du lancement du jeu.",
  "telemetry.waiting_game": "En attente du lancement du jeu.",
  "telemetry.no_port": "Port de télémétrie non trouvé dans Game.log.",
  "telemetry.schema_missing": "Schéma de télémétrie indisponible.",
  "telemetry.disconnected": "Télémétrie déconnectée, nouvelle tentative en cours.",

  "tele.title": "Télémétrie du jeu",
  "tele.explain":
    "Pour lire des informations précises (vaisseau, zone, saut quantique), l'application active la télémétrie locale de Star Citizen. Elle modifie uniquement :",
  "tele.change_cfg": "le fichier user.cfg du jeu (une ligne ajoutée, copie de sauvegarde conservée) ;",
  "tele.change_env":
    "deux variables d'environnement utilisateur : GRPC_CLIENT_SERVER_ENABLED et GRPC_CLIENT_SERVER_PORT.",
  "tele.reversible": "Tout est réversible avec le bouton « Désactiver ». Aucun autre fichier du jeu n'est touché.",
  "tele.enable": "Activer",
  "tele.disable": "Désactiver",
  "tele.state": "État",
  "tele.state_on": "Activée",
  "tele.state_off": "Désactivée",
  "tele.state_partial": "Partiellement activée",
  "tele.state_unknown": "Jeu introuvable",
  "tele.restart": "Redémarrez complètement le RSI Launcher pour que les variables soient prises en compte.",
  "tele.disabled_done": "Télémétrie désactivée.",
  "tele.linux_title": "Linux",
  "tele.linux_hint":
    "Ajoute ces lignes à ton script de lancement du jeu (les variables d'environnement ne sont pas modifiées par l'application) :",
  "tele.game_dir": "Dossier du jeu",
  "tele.game_dir_auto": "Détection automatique",
  "tele.pick": "Choisir le dossier…",
  "tele.pick_hint": "Dossier du canal (ex. …/StarCitizen/LIVE), celui qui contient Bin64.",
  "tele.clear_dir": "Réinitialiser",

  "setup.game_not_found":
    "Jeu introuvable : lance Star Citizen une fois, ou choisis le dossier du jeu.",
  "setup.invalid_game_dir": "Ce dossier ne contient pas Bin64/StarCitizen.exe.",
  "setup.failed": "L'opération a échoué.",
  "error.details": "Détails",
  "error.unknown": "Erreur inattendue.",
};

export const EN: Dict = {
  "app.title": "SC Rich Presence",
  "app.paused": "Presence paused",
  "app.unofficial":
    "Community app, not affiliated with Cloud Imperium Games (CIG) or Roberts Space Industries.",

  "update.available": "Update available:",
  "update.install": "Install",
  "update.later": "Later",
  "update.installing": "Installing…",
  "tab.settings": "Settings",
  "tab.diagnostic": "Diagnostics",
  "tab.telemetry": "Telemetry",

  "settings.show": "Show in presence",
  "settings.show_activity": "Activity",
  "settings.show_ship": "Ship",
  "settings.show_role": "Crew role",
  "settings.show_system": "System",
  "settings.show_zone": "Zone",
  "settings.show_quantum": "Quantum jump",
  "settings.show_session_time": "Session time",
  "settings.show_region": "Server region",
  "settings.show_handle": "RSI handle",
  "settings.show_profile_button": "RSI Profile button",
  "settings.show_uec": "aUEC balance",
  "settings.show_uec_note": "publicly visible on your Discord profile",
  "settings.org_url": "Organization link",
  "settings.org_url_hint": "https:// URL shown as a button (optional)",
  "settings.language": "Language",
  "settings.autostart": "Launch at Windows startup",
  "settings.save_failed": "Could not save settings.",
  "settings.autostart_failed": "Could not change launch at startup.",

  "preview.title": "Discord preview",
  "preview.playing": "Playing",
  "preview.game_name": "Star Citizen",
  "preview.idle": "No presence published right now (game closed or paused).",
  "preview.remaining": "left",
  "preview.elapsed": "elapsed",
  "preview.demo": "Demo mode: sample state, nothing is sent to Discord.",

  "diag.game": "Game",
  "diag.game_none": "Game not detected",
  "diag.game_unknown": "detected (unknown folder)",
  "diag.log": "Log (Game.log)",
  "diag.telemetry": "Telemetry",
  "diag.discord": "Discord",
  "diag.discord_ok": "Connected",
  "diag.discord_off": "Not connected",
  "diag.data": "Data version",
  "diag.state_ok": "OK",
  "diag.state_waiting": "Waiting",
  "diag.state_off": "Off",

  "log.missing": "Game.log not found: launch the game or pick its folder.",
  "log.waiting_game": "Waiting for the game to start.",
  "telemetry.waiting_game": "Waiting for the game to start.",
  "telemetry.no_port": "Telemetry port not found in Game.log.",
  "telemetry.schema_missing": "Telemetry schema unavailable.",
  "telemetry.disconnected": "Telemetry disconnected, retrying.",

  "tele.title": "Game telemetry",
  "tele.explain":
    "To read precise information (ship, zone, quantum jump), the app enables Star Citizen's local telemetry. It only changes:",
  "tele.change_cfg": "the game's user.cfg file (one line added, a backup copy is kept);",
  "tele.change_env":
    "two user environment variables: GRPC_CLIENT_SERVER_ENABLED and GRPC_CLIENT_SERVER_PORT.",
  "tele.reversible": "Everything is reversible with the \"Disable\" button. No other game file is touched.",
  "tele.enable": "Enable",
  "tele.disable": "Disable",
  "tele.state": "Status",
  "tele.state_on": "Enabled",
  "tele.state_off": "Disabled",
  "tele.state_partial": "Partially enabled",
  "tele.state_unknown": "Game not found",
  "tele.restart": "Fully restart the RSI Launcher so the variables are picked up.",
  "tele.disabled_done": "Telemetry disabled.",
  "tele.linux_title": "Linux",
  "tele.linux_hint":
    "Add these lines to your game launch script (the app does not change environment variables):",
  "tele.game_dir": "Game folder",
  "tele.game_dir_auto": "Automatic detection",
  "tele.pick": "Choose folder…",
  "tele.pick_hint": "Channel folder (e.g. …/StarCitizen/LIVE), the one containing Bin64.",
  "tele.clear_dir": "Reset",

  "setup.game_not_found":
    "Game not found: launch Star Citizen once, or pick the game folder.",
  "setup.invalid_game_dir": "This folder does not contain Bin64/StarCitizen.exe.",
  "setup.failed": "The operation failed.",
  "error.details": "Details",
  "error.unknown": "Unexpected error.",
};

export const DICTS: Record<Lang, Dict> = { fr: FR, en: EN };

/** Traduit une clé ; renvoie la clé elle-même si elle est inconnue. */
export function translate(lang: Lang, key: string): string {
  return DICTS[lang][key] ?? key;
}

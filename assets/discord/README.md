# Icônes Discord Rich Presence

Six icônes génériques (PNG 1024×1024), créations originales du projet : aucune ressource CIG/RSI. Les sources vectorielles sont dans `src/*.svg`.

| Clé (nom de fichier) | Usage |
|---|---|
| `logo` | logo du projet |
| `ship` | en vaisseau |
| `ground` | en véhicule terrestre |
| `onfoot` | à pied |
| `eva` | EVA (sortie extravéhiculaire) |
| `menu` | menus / hors jeu |

## Mise en ligne sur Discord

1. Ouvrir le [Discord Developer Portal](https://discord.com/developers/applications) et créer (ou ouvrir) l'application dont l'ID est utilisé par l'application.
2. Aller dans **Rich Presence** puis **Art Assets**.
3. Téléverser chaque PNG avec une **clé identique au nom du fichier, sans extension** (`ship.png` devient `ship`, etc.).
4. Enregistrer et patienter : la propagation peut prendre quelques minutes (parfois davantage) avant que les images apparaissent dans la présence.

Les logos constructeur `mfr_<code>` (utilisés en `small_image`) ne sont pas fournis en v1. Discord ignore normalement une clé `small_image` inconnue ; ce point reste à confirmer (tâche 15).

## English

Six generic 1024×1024 PNG icons, original to this project (no CIG/RSI assets); vector sources are in `src/`. To use them: open your application in the Discord Developer Portal, go to **Rich Presence → Art Assets**, and upload each PNG with the asset key equal to the file name without extension (`ship`, `ground`, `onfoot`, `eva`, `menu`, `logo`). Allow some time for propagation. Manufacturer logos (`mfr_*`, small image) are not provided in v1; Discord is expected to ignore an unknown small image key, to be confirmed in task 15.

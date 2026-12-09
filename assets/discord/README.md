# Discord Rich Presence icons

Six generic icons (1024×1024 PNG), original to this project: no CIG/RSI assets. The vector sources are in `src/*.svg`.

| Key (file name) | Used for |
|---|---|
| `logo` | menus, loading and anything else not listed below |
| `ship` | in a ship with neither photo nor manufacturer logo |
| `ground` | in a ground vehicle with neither photo nor manufacturer logo |
| `onfoot` | on foot |
| `eva` | EVA (extravehicular activity) |
| `menu` | no longer used: the menu shows `logo` |

## Uploading to Discord

1. Open the [Discord Developer Portal](https://discord.com/developers/applications) and create (or open) the application whose ID the app uses.
2. Go to **Rich Presence**, then **Art Assets**.
3. Upload each PNG with a **key equal to the file name, without extension** (`ship.png` becomes `ship`, etc.).
4. Save and wait: it can take a few minutes (sometimes longer) before the images show up in the presence.

Ship, planet and manufacturer images are not Discord assets: they are hosted in [`assets/game/`](../game/README.md) and sent as URLs. An image in `assets/game/icons/` with the same key replaces the asset uploaded here.

# Discord Rich Presence icons (fallback)

**Nothing here needs to be uploaded to Discord.** The generic icons the app shows (`logo`, `ship`, `ground`, `onfoot`, `eva`) are hosted in [`assets/game/icons/`](../game/README.md) and sent to Discord as URLs, like the ship, planet and manufacturer images.

The six 1024×1024 PNGs in this folder are an older set, original to this project (no CIG/RSI assets), with their vector sources in `src/*.svg`. They only matter as a fallback: when a key is missing from the `icons` list of `data/sc-rpc-data.json`, the app sends the bare key, and Discord then looks for an Art Asset with that name.

| Key (file name) | Used for |
|---|---|
| `logo` | menus, loading and anything else not listed below |
| `ship` | in a ship with neither photo nor manufacturer logo |
| `ground` | in a ground vehicle with neither photo nor manufacturer logo |
| `onfoot` | on foot |
| `eva` | EVA (extravehicular activity) |
| `menu` | no longer used: the menu shows `logo` |

## Uploading to Discord (optional)

1. Open the [Discord Developer Portal](https://discord.com/developers/applications) and open the application whose ID the app uses.
2. Go to **Rich Presence**, then **Art Assets**.
3. Upload each PNG with a **key equal to the file name, without extension** (`ship.png` becomes `ship`, etc.).
4. Save and wait: it can take a few minutes (sometimes longer) before the images show up in the presence.

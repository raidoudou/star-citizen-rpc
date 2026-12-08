# Discord Rich Presence icons

Six generic icons (1024×1024 PNG), original to this project: no CIG/RSI assets. The vector sources are in `src/*.svg`.

| Key (file name) | Used for |
|---|---|
| `logo` | project logo |
| `ship` | in a ship |
| `ground` | in a ground vehicle |
| `onfoot` | on foot |
| `eva` | EVA (extravehicular activity) |
| `menu` | menus / not in game |

## Uploading to Discord

1. Open the [Discord Developer Portal](https://discord.com/developers/applications) and create (or open) the application whose ID the app uses.
2. Go to **Rich Presence**, then **Art Assets**.
3. Upload each PNG with a **key equal to the file name, without extension** (`ship.png` becomes `ship`, etc.).
4. Save and wait: it can take a few minutes (sometimes longer) before the images show up in the presence.

Manufacturer logos `mfr_<code>` (used as `small_image`) are not provided in v1. Discord should ignore an unknown `small_image` key; this is still to be confirmed (task 15).

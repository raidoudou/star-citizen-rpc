# SC Rich Presence

*[Version française](README.fr.md)*

> [!WARNING]
> **Early access.** The app works, but expect rough edges. The game's telemetry is currently not available in recent builds, so for now the app mostly relies on `Game.log`: see [What it shows](#what-it-shows) for what that means. Bugs and ideas are welcome in the [issues](https://github.com/raidoudou/star-citizen-rpc/issues).

A community, open-source (MIT) app that shows what you are doing in Star Citizen in your Discord status.

<p align="center">
  <img src="docs/presence.gif" alt="A Discord profile card whose Star Citizen status changes: main menu, on foot on Hurston, piloting a Perseus in quantum travel, dead in Arena Commander" width="640">
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/fankit/MadeByTheCommunity_White.png">
    <img src="assets/fankit/MadeByTheCommunity_Black.png" alt="Made By The Community" width="140">
  </picture>
</p>

> **This is an unofficial Star Citizen fan project, not affiliated with the Cloud Imperium group of companies. All content in this project not authored by its author or contributors is the property of its respective owners.**
>
> This project is not endorsed by or affiliated with the Cloud Imperium or Roberts Space Industries group of companies. All game content and materials are copyright Cloud Imperium Rights LLC and Cloud Imperium Rights Ltd. Star Citizen®, Squadron 42®, Roberts Space Industries®, and Cloud Imperium® are registered trademarks of Cloud Imperium Rights LLC. All rights reserved.
>
> The official website is [robertsspaceindustries.com](https://robertsspaceindustries.com). This project follows the [Star Citizen Fankit and Fandom FAQ](https://support.robertsspaceindustries.com/hc/en-us/articles/360006895793-Star-Citizen-Fankit-and-Fandom-FAQ) and the Fankit Agreement: it is free and non-commercial, with no paid version, donations or ads.
>
> The app reads the `Game.log` file and the local telemetry the game exposes, and the only game file it changes is `user.cfg`, to turn that telemetry on. It does not read game memory, inject anything or install hooks. Use it at your own risk.

## What it shows

From `Game.log` alone, which works today:

- the star system, the zone (armistice zone or jurisdiction) and the server region;
- the main menu, Arena Commander and Star Marine modes, and the session time;
- whether you are downed or dead, your active contract and whether you are in prison;
- your RSI handle, and optionally your session kills and deaths.

With the game's telemetry, once a game build offers it again (see [Telemetry](#telemetry-optional)):

- whether you are flying, on foot or in EVA;
- your ship and crew role;
- the flight phase (in space, in atmosphere, landing, landed) and quantum travel. Game 5.0 adds the destination and a countdown to the telemetry: the app reads them, but they could not be tested in game yet;
- optionally your aUEC balance.

The presence can also show two buttons: your RSI profile (optional) and your organization's page. Without an organization link, the second button leads to this project's GitHub page.

You can turn each piece of information on or off in the **Settings** tab, and the app shows a preview of the result.

<p align="center">
  <img src="docs/screenshot-app.png" alt="The app's Settings tab, with the Discord preview at the top and the list of information to show" width="380">
</p>

## Installation

1. Download the latest Windows installer (`.exe`) from the [Releases](https://github.com/raidoudou/star-citizen-rpc/releases/latest) page.
2. Windows SmartScreen may say "Windows protected your PC", because the installer is not signed with a paid certificate yet. Click **More info**, then **Run anyway**.
3. Start the app. It runs from the system tray, and the Discord desktop app must be open.

The app checks for updates when it starts, then every 6 hours, and offers to install them. You can also check at any time from **Settings**, under **Updates**.

## Telemetry (optional)

Without telemetry the app only reads `Game.log`, and you get the list above minus the telemetry part.

To get the rest, open the **Telemetry** tab and click **Enable**. The app adds four keys to `user.cfg`: `grpc.client.server.enabled`, `grpc.client.server.address` (`127.0.0.1:50051`, so only your own machine can connect), `grpc.client.server.port` and `server.game.telemetry.enabled`. Each game version ignores the keys it does not know. Restart the game afterwards. The app reads the actual port from `Game.log`.

**Disable** removes these lines or puts back their original values. Your other `user.cfg` edits stay as they are.

Since version 5.0, also turn on **Game Telemetry** in the game options (FOIP section, at the bottom). The game then makes a passphrase and keeps it in your profile (`user\client\0\Profiles\default\attributes.xml`). The app reads it on every connection: there is nothing to copy, and a regenerated passphrase is picked up on its own. Leave **Game Telemetry Actions** off and **Local Services Access** on **Local Only**: the app only reads, and never triggers anything in game.

> [!NOTE]
> Some game builds start no telemetry server, even with it enabled: the **Diagnostics** tab then says "Telemetry is not available in this game build". The app falls back on `Game.log`, and uses the telemetry again on its own once a game build offers it.

## Uninstalling

Before you uninstall, open the **Telemetry** tab and click **Disable** for each install where you enabled it (LIVE, PTU...). The button acts on the running game, otherwise on the folder set in the settings, otherwise on LIVE. The uninstaller does not do this for you.

If you have already uninstalled, at most this is left behind:

- the `grpc.client.server.*` and `server.game.telemetry.enabled` lines in `user.cfg`, in the channel folder (for example `C:\Program Files\Roberts Space Industries\StarCitizen\LIVE`). Delete them, along with `user.cfg.scrpc.bak` next to the file if it exists.
- with an older version of the app only, the user environment variables `GRPC_CLIENT_SERVER_ENABLED` and `GRPC_CLIENT_SERVER_PORT`. Delete them in **Edit environment variables for your account** (Start menu), or in PowerShell:

  ```powershell
  [Environment]::SetEnvironmentVariable('GRPC_CLIENT_SERVER_ENABLED', $null, 'User')
  [Environment]::SetEnvironmentVariable('GRPC_CLIENT_SERVER_PORT', $null, 'User')
  ```

  If one of these variables existed before you installed the app, set its old value back instead.

## Privacy

- The app never shows or stores the shard or the server address.
- The aUEC balance only appears if you tick its option, which is off by default. Keep in mind that your Discord profile is public.
- The app only talks to the local Discord client and to GitHub, for app updates and for its data (log rules, ships, image list). Discord loads the presence images from GitHub too.

## Linux

Windows is the main platform; Linux support is best effort (AppImage and `.deb`). Set the game folder in the settings, and the app reads the log and the telemetry and tries the standard Discord socket. It does not detect Wine, Proton or Lutris, and Flatpak Discord may not work.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) to fix a log rule, add a ship or run the tests.

## License

The code and the project's own files are under the [MIT](LICENSE) license.

The license does not cover Star Citizen material: the images in [`assets/game/`](assets/game/README.md) (ships, planets, manufacturer logos, the Star Citizen logo and an in-game screenshot) and the logos in `assets/fankit/` are the property of Cloud Imperium Rights LLC and Cloud Imperium Rights Ltd. or of their respective owners, and are used under the Fankit Agreement. Images taken from the [Star Citizen Wiki](https://starcitizen.tools) are also under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), like their adapted versions here; each one is credited in [assets/game/CREDITS.md](assets/game/CREDITS.md). Star Citizen names, ship names and other game content are theirs too.

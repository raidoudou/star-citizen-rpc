# SC Rich Presence

> [!WARNING]
> **Early access.** The app works, but expect rough edges. The game's telemetry is currently not available in recent builds, so for now the app mostly relies on `Game.log`: see [Telemetry](#telemetry-optional) for what that means. Bugs and ideas are welcome in the [issues](https://github.com/raidoudou/star-citizen-rpc/issues).

A community, open-source (MIT) app that shows what you are doing in Star Citizen in your Discord status. It can show whether you are flying, on foot, in EVA or in the main menu, your ship and crew role, the flight phase (in space, in atmosphere, landing, landed, quantum travel), whether you are downed or dead, your active contract, whether you are in prison, Arena Commander and Star Marine modes, the star system and your session time. Session kills and deaths are optional.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/fankit/MadeByTheCommunity_White.png">
    <img src="assets/fankit/MadeByTheCommunity_Black.png" alt="Made By The Community" width="140">
  </picture>
</p>

> **This is an unofficial Star Citizen fan project, not affiliated with the Cloud Imperium group of companies. All content on this site not authored by its host or users are property of their respective owners.**
>
> This site is not endorsed by or affiliated with the Cloud Imperium or Roberts Space Industries group of companies. All game content and materials are copyright Cloud Imperium Rights LLC and Cloud Imperium Rights Ltd.. Star Citizen®, Squadron 42®, Roberts Space Industries®, and Cloud Imperium® are registered trademarks of Cloud Imperium Rights LLC. All rights reserved.
>
> The official website is [robertsspaceindustries.com](https://robertsspaceindustries.com). This project follows the [Star Citizen Fankit and Fandom FAQ](https://support.robertsspaceindustries.com/hc/en-us/articles/360006895793-Star-Citizen-Fankit-and-Fandom-FAQ) and the Fankit Agreement: it is free and non-commercial, with no paid version, donations or ads.
>
> The app reads the `Game.log` file and the local telemetry the game exposes, and the only game file it changes is `user.cfg`, to turn that telemetry on. It does not read game memory, inject anything or install hooks. Use it at your own risk.

## Installation

1. Download the latest Windows installer (`.exe`) from the [Releases](https://github.com/raidoudou/star-citizen-rpc/releases/latest) page.
2. Windows SmartScreen may say "Windows protected your PC", because the installer is not signed with a paid certificate yet. Click **More info**, then **Run anyway**.
3. Start the app. It runs from the system tray, and the Discord desktop app must be open.

The app checks for updates when it starts, then every 6 hours, and offers to install them. You can also check at any time from **Settings**, under **Updates**.

## Telemetry (optional)

Without telemetry the app only reads `Game.log`. You still get the star system, the main menu and the session time, but not the ship, the crew role or the detailed activity.

> [!NOTE]
> Recent game builds start no telemetry server, even with it enabled: the **Diagnostics** tab then says "Telemetry is not available in this game build". The app falls back on `Game.log`, and uses the telemetry again on its own once a game build offers it.

To get them, open the **Telemetry** tab and click **Enable**. The app adds four keys to `user.cfg`: `grpc.client.server.enabled`, `grpc.client.server.address` (`127.0.0.1:50051`, so only your own machine can connect), `grpc.client.server.port` and `server.game.telemetry.enabled`. Each game version ignores the keys it does not know. Restart the game afterwards. The app reads the actual port from `Game.log`.

**Disable** removes these lines or puts back their original values. Your other `user.cfg` edits stay as they are.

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
- You can turn each piece of information (ship, zone, region, RSI handle, buttons...) on or off in the **Settings** tab.
- The presence can show two buttons: your RSI profile (optional) and your organization's page. Without an organization link, the second button leads to this project's GitHub page.
- The app only talks to the local Discord client and to GitHub, for app updates and log rule updates.

## Linux

Windows is the main platform; Linux support is best effort (AppImage and `.deb`). Set the game folder in the settings, and the app reads the log and the telemetry and tries the standard Discord socket. It does not detect Wine, Proton or Lutris, and Flatpak Discord may not work.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) to fix a log rule, add a ship or run the tests.

## License

The code and the project's own files are under the [MIT](LICENSE) license.

The license does not cover Star Citizen material: the images in [`assets/game/`](assets/game/README.md) (ships, manufacturer logos) and the logos in `assets/fankit/` are the property of Cloud Imperium Rights LLC and Cloud Imperium Rights Ltd. or of their respective owners, and are used under the Fankit Agreement. Images taken from the [Star Citizen Wiki](https://starcitizen.tools) are also under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), like their adapted versions here; each one is credited in [assets/game/CREDITS.md](assets/game/CREDITS.md). Star Citizen names, ship names and other game content are theirs too. The icons in `assets/discord/` are original to this project and are under the MIT license.

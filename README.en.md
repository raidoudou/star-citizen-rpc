# SC Rich Presence

[Version française](README.md)

A community, open-source (MIT) app that shows your Star Citizen activity in your Discord status: activity (flying, on foot, EVA, main menu), ship and crew role, flight (in space, in atmosphere, landing, landed, quantum travel), downed or dead, active contract, prison, Arena Commander and Star Marine, star system, session time, and optionally session kills/deaths.

![Presence preview](docs/screenshot.png)

*Screenshot: coming soon (`docs/screenshot.png` does not exist yet).*

> **Not affiliated with Cloud Imperium Games.** Star Citizen and Roberts Space Industries are trademarks of Cloud Imperium Games (CIG). This is an unofficial fan project. It reads the `Game.log` file and the local telemetry the game exposes, and only modifies `user.cfg` to enable that telemetry. It does not read game memory, inject anything or install hooks. Use at your own risk.

## Installation

1. Download the latest Windows installer (`.exe`) from the [Releases](https://github.com/raidoudou/star-citizen-rpc/releases/latest) page.
2. Windows SmartScreen may show "Windows protected your PC", because the installer is not yet signed with a paid certificate. Click **More info**, then **Run anyway**.
3. Start the app: it lives in the system tray. The Discord desktop app must be running.

The app checks for updates at startup and offers to install them.

## Telemetry (optional)

Without telemetry the app only uses `Game.log`: you keep the star system, main menu and session time, but not the ship, crew role or detailed activity. To get them, open the **Telemetry** tab and click **Enable**. The app adds the keys `grpc.client.server.enabled`, `grpc.client.server.address` (`127.0.0.1:50051`, local machine only), `grpc.client.server.port` and `server.game.telemetry.enabled` to `user.cfg`; the game ignores the ones its version does not know. Then restart the game. **Disable** reverts these changes: only these lines are removed or set back to their original values, and your other `user.cfg` edits are kept. The actual port is read from `Game.log`.

## Uninstalling

Before uninstalling, open the **Telemetry** tab and click **Disable** for each install where you enabled it (LIVE, PTU...). The button acts on the running game, otherwise on the folder set in the settings, otherwise on LIVE. The uninstaller does not do this for you.

If you already uninstalled, at most this remains:

- the `grpc.client.server.*` and `server.game.telemetry.enabled` lines in `user.cfg` (channel folder, for example `C:\Program Files\Roberts Space Industries\StarCitizen\LIVE`): delete them, and `user.cfg.scrpc.bak` next to it if present;
- only with an older version of the app, the user environment variables `GRPC_CLIENT_SERVER_ENABLED` and `GRPC_CLIENT_SERVER_PORT`: delete them in **Edit environment variables for your account** (Start menu), or in PowerShell:

  ```powershell
  [Environment]::SetEnvironmentVariable('GRPC_CLIENT_SERVER_ENABLED', $null, 'User')
  [Environment]::SetEnvironmentVariable('GRPC_CLIENT_SERVER_PORT', $null, 'User')
  ```

  If one of these variables existed before you installed the app, set its old value back instead.

## Privacy

- The shard and server address are never shown or stored.
- The aUEC balance is only shown if you tick the matching option (unticked by default). Note that your Discord profile is public.
- Each piece of information (ship, zone, region, RSI handle, buttons...) is toggled in the **Settings** tab.
- The only network access is the local Discord client and GitHub (app updates and log-rule updates).

## Linux (bonus)

Windows is the reference platform. Linux is best-effort (AppImage and `.deb`): set the game folder in the settings, and the app reads the log and telemetry and tries the standard Discord socket. No Wine/Proton/Lutris detection and no guarantee for Flatpak Discord.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) (fix a log rule, add a ship, run the tests).

## License

[MIT](LICENSE).
